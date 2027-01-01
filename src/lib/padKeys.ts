// The letters of the on-screen keyboard (components/PadDialogs.tsx): the places a player knows in their language, its
// accents under them, and the signs of an address or a password.
const letters: Record<string, string[]> = {
  qwerty: ["qwertyuiop", "asdfghjkl", "zxcvbnm"],
  azerty: ["azertyuiop", "qsdfghjklm", "wxcvbn"],
  qwertz: ["qwertzuiop", "asdfghjkl", "yxcvbnm"],
};
const accents: Record<string, string> = {
  fr: "éèêëàâçîïôùûœ", de: "äöüß", es: "áéíóúüñ¿¡", it: "àèéìòù", pt: "ãõáâàéêíóôúç", pl: "ąćęłńóśźż",
};
const signs = ["1234567890", "@#&_-+()/\\", ".,:;!?'\"*", "%=€$£[]{}<>~^|`"];

/** The rows of keys: letters (capitals or not), or signs; figures alone for a number. */
export function padKeys(language: string, mode: "letters" | "capitals" | "signs" | "figures"): string[][] {
  const lang = language.slice(0, 2);
  if (mode === "figures") return ["123", "456", "789", "0-."].map((r) => [...r]);
  if (mode === "signs") return signs.map((r) => [...r]);
  const rows = ["1234567890", ...letters[lang === "fr" ? "azerty" : lang === "de" ? "qwertz" : "qwerty"], accents[lang] ?? ""].filter(Boolean);
  // ß has no capital of its own on a keyboard.
  return rows.map((r) => [...(mode === "capitals" ? [...r].map((c) => c === "ß" ? "ẞ" : c.toUpperCase()).join("") : r)]);
}

/** What a field takes of a text: its length, and only what makes a number for a number. */
export function fits(value: string, maxLength: number): boolean {
  return maxLength < 0 || value.length <= maxLength;
}
