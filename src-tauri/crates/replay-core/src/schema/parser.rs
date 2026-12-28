//! Schema parser: `CSVCMsg_FlattenedSerializer` -> Schema (Go `Parser.ParsePacket`,
//! `OnServerInfo`, `OnDemoClassInfo`), plus field name collision resolution.

use std::collections::HashMap;

use super::field_type::is_pointer_type;
use super::model::{Field, FieldId, FieldModel, Schema, SerializerId, ServerClass};
use crate::wire::{CDemoClassInfo, CsvcMsgFlattenedSerializer, CsvcMsgServerInfo};

const MAX_POLYMORPHIC_FIELDS: i32 = 64;
const MAX_POLY_SERIALIZER_IDS: i32 = 4096;

impl Schema {
    pub fn on_server_info(&mut self, m: &CsvcMsgServerInfo) {
        let max_classes = m.max_classes.unwrap_or(0) as f64;
        if max_classes > 0.0 {
            self.class_id_size = (max_classes.log2().floor() as u32) + 1;
        } else {
            self.class_id_size = 0;
        }
    }

    pub fn on_demo_class_info(&mut self, m: &CDemoClassInfo) {
        for c in &m.classes {
            let class_id = c.class_id.unwrap_or(0);
            let network_name = c.network_name.clone().unwrap_or_default();
            let poly_count = self
                .serializers_by_name
                .get(&network_name)
                .map(|&sid| self.max_poly_id(sid))
                .map(|m| if m >= 0 { (m + 1) as usize } else { 0 })
                .unwrap_or(0);
            let class = ServerClass {
                class_id,
                name: network_name.clone(),
                serializer: self.serializers_by_name.get(&network_name).copied(),
                poly_count,
            };
            self.classes.insert(class_id, class);
            self.classes_by_name.insert(network_name, class_id);
        }
    }

    /// `serializer.maxPolyID` — highest polymorphic serializer id reachable.
    pub fn max_poly_id(&self, sid: SerializerId) -> i32 {
        let mut memo: HashMap<SerializerId, i32> = HashMap::new();
        let mut visiting = std::collections::HashSet::new();
        let (m, _) = self.max_poly_id_rec(sid, &mut memo, &mut visiting);
        m
    }

    fn max_poly_id_rec(
        &self,
        sid: SerializerId,
        memo: &mut HashMap<SerializerId, i32>,
        visiting: &mut std::collections::HashSet<SerializerId>,
    ) -> (i32, bool) {
        if let Some(&v) = memo.get(&sid) {
            return (v, true);
        }
        if visiting.contains(&sid) {
            return (-1, false);
        }
        visiting.insert(sid);
        let mut max_id: i32 = -1;
        let mut complete = true;
        let mut consider = |m: i32, ok: bool| -> (i32, bool) {
            if m > max_id {
                max_id = m;
            }
            if !ok {
                complete = false;
            }
            (max_id, complete)
        };
        let fields: Vec<FieldId> = self.serializers[sid].fields.clone();
        for fid in fields {
            let f = &self.fields[fid];
            let _ = consider(f.poly_serializer_id, true);
            if let Some(s) = f.serializer {
                let (m, ok) = self.max_poly_id_rec(s, memo, visiting);
                let _ = consider(m, ok);
            }
            for &pt in &f.poly_types {
                let (m, ok) = self.max_poly_id_rec(pt, memo, visiting);
                let _ = consider(m, ok);
            }
        }
        visiting.remove(&sid);
        if complete {
            memo.insert(sid, max_id);
        }
        (max_id, complete)
    }

    /// Parse a `CSVCMsg_FlattenedSerializer` message body (the message bytes).
    pub fn parse_flattened_serializer(
        &mut self,
        msg: &CsvcMsgFlattenedSerializer,
    ) -> Result<(), String> {
        let first_poly_id = self.next_poly_id;

        // field index -> field id (fields are shared across serializers)
        let mut fields_map: HashMap<i32, FieldId> = HashMap::new();
        // All serializer ids of this message, including shadowed instances.
        let mut created_serializers: Vec<SerializerId> = Vec::new();

        for s in &msg.serializers {
            let name = sym(msg, s.serializer_name_sym);
            let sid = self.new_serializer(name.clone());
            created_serializers.push(sid);

            for &idx in &s.fields_index {
                let fid = match fields_map.get(&idx) {
                    Some(&fid) => fid,
                    None => {
                        let f_msg = msg
                            .fields
                            .get(idx as usize)
                            .ok_or("field index out of range")?;
                        let fid = self.build_field(msg, f_msg, first_poly_id)?;
                        fields_map.insert(idx, fid);
                        fid
                    }
                };
                self.add_field(sid, fid);
            }
            self.serializers_by_name.insert(name.clone(), sid);

            if let Some(&cid) = self.classes_by_name.get(&name) {
                let poly_count = (self.max_poly_id(sid) + 1).max(0) as usize;
                if let Some(c) = self.classes.get_mut(&cid) {
                    c.serializer = Some(sid);
                    c.poly_count = poly_count;
                }
            }
        }

        self.resolve_field_name_collisions(&created_serializers);
        Ok(())
    }

    fn build_field(
        &mut self,
        msg: &CsvcMsgFlattenedSerializer,
        f: &crate::wire::ProtoFlattenedSerializerFieldT,
        first_poly_id: i32,
    ) -> Result<FieldId, String> {
        let var_name = sym(msg, f.var_name_sym);
        let var_type = sym(msg, f.var_type_sym);
        let send_node = sym(msg, f.send_node_sym);
        let serializer_name = sym(msg, f.field_serializer_name_sym);
        let encoder = sym(msg, f.var_encoder_sym);

        let ft = super::field_type::parse_field_type(&var_type)
            .ok_or_else(|| format!("bad field type {var_type}"))?;

        let mut poly_types: Vec<SerializerId> = Vec::new();
        if !f.polymorphic_types.is_empty() {
            // [0] = own serializer, [1..] = polymorphic alternatives
            let own = self
                .serializers_by_name
                .get(&serializer_name)
                .copied()
                .ok_or_else(|| {
                    format!("polymorphic field {var_name}: unknown serializer {serializer_name}")
                })?;
            poly_types.push(own);
            for t in &f.polymorphic_types {
                let name = sym(msg, t.polymorphic_field_serializer_name_sym);
                let alt = self
                    .serializers_by_name
                    .get(&name)
                    .copied()
                    .ok_or_else(|| {
                        format!("polymorphic field {var_name}: unknown serializer {name}")
                    })?;
                poly_types.push(alt);
            }
        }

        let mut encoder = encoder;
        if var_name == "m_flSimulationTime" || var_name == "m_flAnimTime" {
            encoder = "simtime".to_string();
        }
        let mut send_node = send_node;
        if send_node == "(root)" {
            send_node = String::new();
        }

        let serializer = if serializer_name.is_empty() {
            None
        } else {
            self.serializers_by_name.get(&serializer_name).copied()
        };

        let fid = self.fields.len();
        self.fields.push(Field {
            var_name: var_name.clone(),
            name: var_name,
            var_type,
            send_node,
            serializer_name,
            encoder,
            encode_flags: f.encode_flags,
            bit_count: f.bit_count,
            low_value: f.low_value,
            high_value: f.high_value,
            field_type: ft.clone(),
            serializer,
            model: FieldModel::Simple,
            poly_types,
            poly_serializer_id: -1,
            decoder: None,
            base_decoder: None,
            child_decoder: None,
        });

        // Determine the field model (Go parser.go logic).
        let has_serializer =
            self.fields[fid].serializer.is_some() || !self.fields[fid].poly_types.is_empty();
        let model = if has_serializer {
            if self.fields[fid].field_type.pointer
                || is_pointer_type(&self.fields[fid].field_type.base_type)
                || !self.fields[fid].poly_types.is_empty()
            {
                if !self.fields[fid].poly_types.is_empty() {
                    if self.next_poly_id - first_poly_id >= MAX_POLYMORPHIC_FIELDS {
                        return Err(format!(
                            "more than {MAX_POLYMORPHIC_FIELDS} polymorphic fields: corrupt schema"
                        ));
                    }
                    if self.next_poly_id >= MAX_POLY_SERIALIZER_IDS {
                        return Err(format!("more than {MAX_POLY_SERIALIZER_IDS} polymorphic fields in all schemas: corrupt demo"));
                    }
                    self.fields[fid].poly_serializer_id = self.next_poly_id;
                    self.next_poly_id += 1;
                }
                FieldModel::FixedTable
            } else {
                FieldModel::VariableTable
            }
        } else if ft.count > 0 && ft.base_type != "char" {
            FieldModel::FixedArray
        } else if ft.base_type == "CUtlVector" || ft.base_type == "CNetworkUtlVectorBase" {
            FieldModel::VariableArray
        } else {
            FieldModel::Simple
        };
        self.set_model(fid, model);

        Ok(fid)
    }

    /// Go `resolveFieldNameCollisions`.
    fn resolve_field_name_collisions(&mut self, serializers: &[SerializerId]) {
        let mut renamed: Vec<FieldId> = Vec::new();
        let mut seen: std::collections::HashSet<FieldId> = std::collections::HashSet::new();

        for &sid in serializers {
            let mut by_name: HashMap<String, FieldId> = HashMap::new();
            for &fid in &self.serializers[sid].fields {
                if let Some(&prev) = by_name.get(&self.fields[fid].name) {
                    if prev != fid && self.fields[prev].send_node != self.fields[fid].send_node {
                        if !self.fields[prev].send_node.is_empty() && seen.insert(prev) {
                            renamed.push(prev);
                        }
                        if !self.fields[fid].send_node.is_empty() && seen.insert(fid) {
                            renamed.push(fid);
                        }
                    }
                }
                by_name.insert(self.fields[fid].name.clone(), fid);
            }
        }

        if renamed.is_empty() {
            return;
        }

        for &fid in &renamed {
            let sn = self.fields[fid].send_node.clone();
            let vn = self.fields[fid].var_name.clone();
            self.fields[fid].name = format!("{sn}.{vn}");
        }

        // Re-key indexes for every serializer containing a renamed field.
        let renamed_set: std::collections::HashSet<FieldId> = renamed.into_iter().collect();
        for &sid in serializers {
            let contains = self.serializers[sid]
                .fields
                .iter()
                .any(|f| renamed_set.contains(f));
            if contains {
                let mut idx = HashMap::with_capacity(self.serializers[sid].fields.len());
                let fields = self.serializers[sid].fields.clone();
                for (i, &fid) in fields.iter().enumerate() {
                    idx.insert(self.fields[fid].name.clone(), i);
                }
                self.serializers[sid].field_indexes = idx;
            }
        }
    }
}

fn sym(msg: &CsvcMsgFlattenedSerializer, p: Option<i32>) -> String {
    match p {
        None => String::new(),
        Some(i) => msg.symbols.get(i as usize).cloned().unwrap_or_default(),
    }
}
