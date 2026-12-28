/** What several textures have in common, as a name for their material. */
export function commonName(names: string[]): string {
  let common = names[0] ?? "";
  for (const name of names) {
    while (!name.toLowerCase().startsWith(common.toLowerCase())) common = common.slice(0, -1);
  }
  return common.replace(/[_\-. ]+$/, "") || (names[0] ?? "");
}
