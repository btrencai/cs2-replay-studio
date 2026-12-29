//! Schema model: Field, Serializer, ServerClass and the FlattenedSerializer
//! parser, ported from Go `field.go`, `serializer.go`, `class.go`, `parser.go`.
//!
//! Data is stored in arenas (Vec) and referenced by index, so cyclic
//! serializer <-> field references are simple integers.

use std::collections::HashMap;

use super::decoder::{Decoder, FixedWidthKind};
use super::field_type::FieldType;
use super::quantized::QuantizedFloatDecoder;

pub type SerializerId = usize;
pub type FieldId = usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldModel {
    Simple,
    FixedArray,
    FixedTable,
    VariableArray,
    VariableTable,
}

/// A schema field. `serializer`/`poly_types` are serializer ids (-1 = none).
#[derive(Debug, Clone)]
pub struct Field {
    pub var_name: String,
    pub name: String,
    pub var_type: String,
    pub send_node: String,
    pub serializer_name: String,
    pub encoder: String,
    pub encode_flags: Option<i32>,
    pub bit_count: Option<i32>,
    pub low_value: Option<f32>,
    pub high_value: Option<f32>,
    pub field_type: FieldType,
    pub serializer: Option<SerializerId>,
    pub model: FieldModel,
    pub poly_types: Vec<SerializerId>, // [0] = field serializer, [1..] variants
    pub poly_serializer_id: i32,       // -1 when not polymorphic
    pub decoder: Option<Decoder>,      // for Simple
    pub base_decoder: Option<Decoder>, // for FixedTable / VariableArray / VariableTable
    pub child_decoder: Option<Decoder>, // VariableArray element decoder
}

#[derive(Debug, Clone, Default)]
pub struct Serializer {
    pub name: String,
    pub fields: Vec<FieldId>,
    pub field_indexes: HashMap<String, FieldId>,
}

#[derive(Debug, Clone, Default)]
pub struct ServerClass {
    pub class_id: i32,
    pub name: String,
    pub serializer: Option<SerializerId>,
    pub poly_count: usize,
}

/// The whole schema graph for one parse packet(s).
#[derive(Debug, Default)]
pub struct Schema {
    pub fields: Vec<Field>,
    pub serializers: Vec<Serializer>,
    pub serializers_by_name: HashMap<String, SerializerId>,
    pub classes: HashMap<i32, ServerClass>,
    pub classes_by_name: HashMap<String, i32>,
    pub class_baselines: HashMap<i32, Vec<u8>>,
    pub class_id_size: u32,
    pub next_poly_id: i32,
    pub has_full_packet: bool,
}

impl Schema {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn new_serializer(&mut self, name: String) -> SerializerId {
        let id = self.serializers.len();
        self.serializers.push(Serializer {
            name,
            ..Default::default()
        });
        id
    }

    pub fn add_field(&mut self, sid: SerializerId, fid: FieldId) {
        let idx = self.serializers[sid].fields.len();
        let name = self.fields[fid].name.clone();
        self.serializers[sid].fields.push(fid);
        self.serializers[sid]
            .field_indexes
            .insert(name, idx as FieldId);
    }

    /// Set the field model and choose decoders — the Go `field.setModel`.
    pub fn set_model(&mut self, fid: FieldId, model: FieldModel) {
        self.fields[fid].model = model;
        match model {
            FieldModel::Simple => {
                let d = self.find_decoder(fid);
                self.fields[fid].decoder = Some(d);
            }
            FieldModel::FixedArray => {
                let d = self.find_decoder(fid);
                self.fields[fid].decoder = Some(d);
            }
            FieldModel::FixedTable => {
                // Fixed pointer: bool then (if polymorphic) a ubitvar type index.
                if !self.fields[fid].poly_types.is_empty() {
                    let poly_id = self.fields[fid].poly_serializer_id;
                    let poly_types = self.fields[fid].poly_types.clone();
                    self.fields[fid].base_decoder = Some(Decoder::PolyPtr {
                        poly_id,
                        poly_types,
                    });
                } else {
                    self.fields[fid].base_decoder = Some(Decoder::Bool);
                }
            }
            FieldModel::VariableArray => {
                self.fields[fid].base_decoder = Some(Decoder::Unsigned);
                let child = self.find_decoder_by_base_type(fid);
                self.fields[fid].child_decoder = Some(child);
            }
            FieldModel::VariableTable => {
                self.fields[fid].base_decoder = Some(Decoder::Unsigned);
            }
        }
    }

    fn find_decoder(&self, fid: FieldId) -> Decoder {
        let f = &self.fields[fid];
        // fixedWidthFactory: encoder fixed8/16/32 for integer base types
        if let Some(d) = fixed_width_decoder(&f.encoder, &f.field_type.base_type) {
            return d;
        }
        let bt = f.field_type.base_type.as_str();
        if let Some(d) = self.type_factory_decoder(fid, bt) {
            return d;
        }
        if f.var_name == "m_iClip1" {
            return Decoder::Ammo;
        }
        if let Some(d) = type_decoder(bt) {
            return d;
        }
        Decoder::Default
    }

    fn find_decoder_by_base_type(&self, fid: FieldId) -> Decoder {
        let f = &self.fields[fid];
        let bt = f
            .field_type
            .generic_type
            .as_ref()
            .map(|g| g.base_type.clone())
            .unwrap_or_default();
        if let Some(d) = fixed_width_decoder(&f.encoder, &bt) {
            return d;
        }
        if let Some(d) = self.type_factory_decoder(fid, &bt) {
            return d;
        }
        if let Some(d) = type_decoder(&bt) {
            return d;
        }
        Decoder::Default
    }

    fn type_factory_decoder(&self, fid: FieldId, bt: &str) -> Option<Decoder> {
        let f = &self.fields[fid];
        match bt {
            "float32" => Some(float_factory(f)),
            "CNetworkedQuantizedFloat" => Some(quantized_factory(f)),
            "uint64" | "CStrongHandle" => Some(if f.encoder == "fixed64" {
                Decoder::Fixed64
            } else {
                Decoder::Unsigned64
            }),
            "Vector" | "VectorWS" | "Vector2D" | "Vector4D" | "Quaternion" | "CTransform"
            | "CTransformWS" => {
                if (bt == "Vector" || bt == "VectorWS") && f.encoder == "normal" {
                    return Some(Decoder::VectorNormal);
                }
                let n = match bt {
                    "Vector2D" => 2,
                    "Vector4D" | "Quaternion" => 4,
                    "CTransform" | "CTransformWS" => 6,
                    _ => 3,
                };
                let d = float_factory(f);
                if n == 3 {
                    Some(Decoder::Vector3(Box::new(d)))
                } else {
                    Some(Decoder::Vector {
                        n,
                        inner: Box::new(d),
                    })
                }
            }
            "QAngle" => Some(qangle_factory(f)),
            _ => None,
        }
    }
}

/// qangle_factory from Go.
fn qangle_factory(f: &Field) -> Decoder {
    if f.encoder == "qangle_precise" {
        return Decoder::QAnglePrecise;
    }
    if let Some(bc) = f.bit_count {
        if bc != 0 {
            if bc >= 32 {
                return Decoder::QAngleNoscale;
            }
            return Decoder::ReadAngle(bc as u32);
        }
    }
    Decoder::QAngleCoord
}

fn float_factory(f: &Field) -> Decoder {
    match f.encoder.as_str() {
        "coord" => return Decoder::FloatCoord,
        "simtime" => return Decoder::SimTime,
        "runetime" => return Decoder::RuneTime,
        _ => {}
    }
    match f.bit_count {
        Some(bc) if bc > 0 && bc < 32 => {
            let q = QuantizedFloatDecoder::new(bc, f.encode_flags, f.low_value, f.high_value)
                .unwrap_or_else(|_| QuantizedFloatDecoder::default_noscale());
            Decoder::Float32Quantized(q)
        }
        _ => Decoder::Noscale,
    }
}

fn quantized_factory(f: &Field) -> Decoder {
    match f.bit_count {
        Some(bc) if bc > 0 && bc < 32 => {
            let q = QuantizedFloatDecoder::new(bc, f.encode_flags, f.low_value, f.high_value)
                .unwrap_or_else(|_| QuantizedFloatDecoder::default_noscale());
            Decoder::Float32Quantized(q)
        }
        _ => Decoder::Noscale,
    }
}

fn fixed_width_decoder(encoder: &str, base_type: &str) -> Option<Decoder> {
    let bits = match encoder {
        "fixed8" => 8,
        "fixed16" => 16,
        "fixed32" => 32,
        _ => return None,
    };
    // If base type has its own factory (float/vector/etc), don't take over.
    const FACTORIES: &[&str] = &[
        "float32",
        "CNetworkedQuantizedFloat",
        "uint64",
        "Vector",
        "VectorWS",
        "Vector2D",
        "Vector4D",
        "Quaternion",
        "CTransform",
        "CTransformWS",
        "CStrongHandle",
        "QAngle",
    ];
    if FACTORIES.contains(&base_type) {
        return None;
    }
    let kind = match base_type {
        "int8"
        | "int16"
        | "int32"
        | "HSequence"
        | "CEntityIndex"
        | "NPC_STATE"
        | "StanceType_t"
        | "RagdollBlendDirection"
        | "BeamType_t"
        | "EntityDisolveType_t"
        | "PrecipitationType_t"
        | "AmmoIndex_t"
        | "TakeDamageFlags_t" => FixedWidthKind::Signed,
        "uint8"
        | "uint16"
        | "uint32"
        | "CHandle"
        | "Color"
        | "CUtlStringToken"
        | "EHandle"
        | "CEntityHandle"
        | "CGameSceneNodeHandle"
        | "AttachmentHandle_t"
        | "MoveCollide_t"
        | "MoveType_t"
        | "RenderMode_t"
        | "RenderFx_t"
        | "SolidType_t"
        | "SurroundingBoundsType_t"
        | "ModelConfigHandle_t"
        | "WeaponState_t"
        | "DoorState_t"
        | "BeamClipStyle_t"
        | "gender_t"
        | "item_definition_index_t"
        | "itemid_t"
        | "style_index_t"
        | "attributeprovidertypes_t"
        | "DamageOptions_t"
        | "ScreenEffectType_t"
        | "MaterialModifyMode_t"
        | "CSWeaponMode"
        | "ESurvivalSpawnTileState"
        | "SpawnStage_t"
        | "ESurvivalGameRuleDecision_t"
        | "RelativeDamagedDirection_t"
        | "CSPlayerState"
        | "MedalRank_t"
        | "CSPlayerBlockingUseAction_t"
        | "MoveMountingAmount_t"
        | "QuestProgress::Reason"
        | "tablet_skin_state_t" => FixedWidthKind::Unsigned,
        _ => FixedWidthKind::Raw,
    };
    let has_decoder = type_decoder(base_type).is_some();
    if !has_decoder {
        return Some(Decoder::FixedWidth {
            bits,
            kind: FixedWidthKind::Raw,
        });
    }
    match kind {
        FixedWidthKind::Signed => Some(Decoder::FixedWidth {
            bits,
            kind: FixedWidthKind::Signed,
        }),
        FixedWidthKind::Unsigned => Some(Decoder::FixedWidth {
            bits,
            kind: FixedWidthKind::Unsigned,
        }),
        FixedWidthKind::Raw => None,
    }
}

/// fieldTypeDecoders from Go (the big table).
fn type_decoder(bt: &str) -> Option<Decoder> {
    let d = match bt {
        "bool" => Decoder::Bool,
        "int8" | "int16" | "int32" => Decoder::Signed,
        "uint8" | "uint16" | "uint32" => Decoder::Unsigned,
        "char" | "CUtlString" | "CUtlSymbolLarge" | "CGlobalSymbol" => Decoder::String,
        "GameTime_t" => Decoder::Noscale,
        "CHandle"
        | "Color"
        | "CUtlStringToken"
        | "EHandle"
        | "CEntityHandle"
        | "CGameSceneNodeHandle"
        | "CStrongHandle" => Decoder::Unsigned,
        "CUtlBinaryBlock" => Decoder::BinaryBlock,
        "HSequence"
        | "CEntityIndex"
        | "NPC_STATE"
        | "StanceType_t"
        | "RagdollBlendDirection"
        | "BeamType_t"
        | "EntityDisolveType_t"
        | "PrecipitationType_t"
        | "AmmoIndex_t"
        | "TakeDamageFlags_t" => Decoder::Signed,
        "AttachmentHandle_t"
        | "MoveCollide_t"
        | "MoveType_t"
        | "RenderMode_t"
        | "RenderFx_t"
        | "SolidType_t"
        | "SurroundingBoundsType_t"
        | "ModelConfigHandle_t"
        | "WeaponState_t"
        | "DoorState_t"
        | "BeamClipStyle_t"
        | "ValueRemapperInputType_t"
        | "ValueRemapperOutputType_t"
        | "ValueRemapperHapticsType_t"
        | "ValueRemapperMomentumType_t"
        | "ValueRemapperRatchetType_t"
        | "PointWorldTextJustifyHorizontal_t"
        | "PointWorldTextJustifyVertical_t"
        | "PointWorldTextReorientMode_t"
        | "PoseController_FModType_t"
        | "ShardSolid_t"
        | "ShatterPanelMode"
        | "gender_t"
        | "item_definition_index_t"
        | "itemid_t"
        | "style_index_t"
        | "attributeprovidertypes_t"
        | "DamageOptions_t"
        | "ScreenEffectType_t"
        | "MaterialModifyMode_t"
        | "CSWeaponMode"
        | "ESurvivalSpawnTileState"
        | "SpawnStage_t"
        | "ESurvivalGameRuleDecision_t"
        | "RelativeDamagedDirection_t"
        | "CSPlayerState"
        | "MedalRank_t"
        | "CSPlayerBlockingUseAction_t"
        | "MoveMountingAmount_t"
        | "QuestProgress::Reason"
        | "tablet_skin_state_t" => Decoder::Unsigned,
        "CBodyComponent" | "CPhysicsComponent" | "CLightComponent" | "CRenderComponent" => {
            Decoder::Component
        }
        "ResourceId_t" => Decoder::Unsigned64,
        _ => return None,
    };
    Some(d)
}
