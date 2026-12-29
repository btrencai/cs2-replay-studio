// Pure parsing for Numeric inputs: returns null for blank/non-finite input so
// callers can ignore invalid edits without committing a partial value.
export function parseNumericInput(
  text: string,
  min: number,
  max: number,
  step = 1,
): number | null {
  const value = Number(text);
  if (text.trim() === "" || !Number.isFinite(value)) return null;
  const rounded = step === 1 ? Math.round(value) : Number(value.toFixed(6));
  return Math.max(min, Math.min(rounded, max));
}
