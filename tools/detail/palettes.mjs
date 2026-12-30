// Never reorder existing swatches. Saved preferences use their ordinal.
const append = {
  'sber-boom-home': ['B6D79E 454A45 96FF87 EBFFCC Фисташковый'],
  'yandex-station-midi': ['FFAE27 DA7317 C97AFF FFF9CF Оранжевый', 'C82876 6A123C 9659FF FFF1FC Малиновый'],
  'yandex-station-duo-max': ['334F42 183929 423879 C8B7FF Зелёный', '762038 1E171E 5C3158 F3C6F0 Бордо'],
  'yandex-station-light-2': [
    'FA745C FF9F92 9946FF FFFBFA Коралловый',
    '67676B 48484F 9450FB FCFEFF Серый',
    '62C937 97D479 9255ED FFFFFF Салатовый',
  ],
};
export function withSwatches(id, bytes) {
  const more = append[id];
  if (!more) return bytes;
  const src = bytes.toString('utf8'),
    p = src.indexOf('\n', src.lastIndexOf('\ncolor ') + 1);
  if (p < 0) throw new Error('No swatches for ' + id);
  return Buffer.from(src.slice(0, p) + '\n' + more.map((s) => 'color ' + s).join('\n') + src.slice(p));
}
