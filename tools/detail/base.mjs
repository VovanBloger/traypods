// Each entry is one native mesh, even when several Bluetooth product IDs
// use it. IDs and finish order match base_frame in app/desktop/src/studio.rs.
export function baseModels() {
  const white = ['Белый', 'f1f2f5'];
  const black = ['Чёрный', '282830'];
  const navy = ['Тёмно-синий', '343f69'];
  const graphite = ['Графитовый', '42434a'];
  const burgundy = ['Бордовый', '773149'];
  const max = [
    ['Серый космос', '54545c'], ['Серебристый', 'd7d9da'], ['Голубой', '9ebacf'],
    ['Розовый', 'efa39b'], ['Зелёный', 'b6c9b6'], ['Тёмная ночь', '30394a'],
    ['Синий', '8499b3'], ['Фиолетовый', 'b4a8c6'],
  ];
  const station = 'Нажмите правой кнопкой на колонку в трее, чтобы выбрать цвет.';
  function family(base, id, category, names, colors, tip, section = 'start') {
    return { base, bytes: 0, id, category, names, colors, tip, section, paint: 0, camera: [0, 0, 0] };
  }
  return [
    family(0, 'apple-airpods-max', 'headphones', ['Apple AirPods Max', 'AirPods Max USB-C', 'AirPods Max 2'],
      max, 'Одна модель для AirPods Max, Max USB-C и Max 2. Цвет зависит от версии и данных наушников.', 'airpods'),
    family(1, 'apple-airpods-pro', 'earbuds', ['Apple AirPods Pro', 'AirPods Pro 2', 'AirPods Pro 2 USB-C', 'AirPods Pro 3'],
      [white], 'Общая анимация для AirPods Pro, Pro 2, Pro 2 USB-C и Pro 3. Для смены режима нужен совместимый канал управления.', 'airpods'),
    family(2, 'apple-airpods', 'earbuds', ['Apple AirPods 1 и 2', 'AirPods', 'AirPods 2'],
      [white], 'Классические AirPods первого и второго поколений с длинной ножкой. TrayPods выбирает модель при подключении.'),
    family(3, 'apple-airpods-3', 'earbuds', ['Apple AirPods 3, 4 и 5', 'AirPods 4', 'AirPods 4 ANC', 'AirPods 5', 'AirPods 5 WCC'],
      [white], 'Общая анимация для AirPods 3, 4, 4 ANC, 5 и 5 WCC. Из этой группы переключение режимов есть только у AirPods 4 с ANC.', 'airpods'),
    family(4, 'beats-solo-3', 'headphones', ['Beats Solo и Studio', 'Beats Solo 3', 'Beats Studio 3', 'Beats Solo Pro'],
      [white], 'Общая модель для Beats Solo 3, Studio 3 и Solo Pro. TrayPods также использует эту форму для других накладных наушников.'),
    family(5, 'beats-flex', 'earbuds', ['Beats Flex и BeatsX', 'BeatsX'],
      [black], 'Beats Flex и BeatsX используют одну анимацию с шейным кабелем.'),
    family(6, 'powerbeats-pro', 'earbuds', ['Powerbeats Pro', 'Powerbeats Pro 2'],
      [black], 'Общая модель для Powerbeats Pro и Powerbeats Pro 2 с заушным креплением.'),
    family(7, 'powerbeats-3', 'earbuds', ['Powerbeats 3'],
      [black], 'TrayPods распознаёт Powerbeats 3 и показывает наушники с заушным креплением и кабелем.'),
    family(8, 'beats-studio-buds', 'earbuds', ['Beats Studio Buds', 'Beats Studio Buds +', 'Beats Studio Buds Plus'],
      [black], 'Общая анимация для Beats Studio Buds и Studio Buds +.'),
    family(9, 'beats-fit-pro', 'earbuds', ['Beats Fit Pro и Powerbeats Fit', 'Powerbeats Fit'],
      [black], 'Beats Fit Pro и Powerbeats Fit используют общую модель с гибкими фиксаторами.'),
    family(10, 'yandex-station-mini-2', 'smart', ['Яндекс Станция Мини 2', 'Станция Мини new', 'Yandex Station Mini 2'],
      [white, navy, graphite, burgundy], station),
    family(11, 'yandex-station-max', 'smart', ['Яндекс Станция Макс', 'Yandex Station Max'],
      [navy, white, graphite, burgundy], station),
    family(12, 'ardor-vault-white', 'gaming', ['ARDOR GAMING Vault White', 'Ardor Vault White'],
      [white], 'Гарнитура с выносным микрофоном. В мастерской можно сравнить оригинал с шаблоном и сделать свои наушники.', 'models'),
    family(13, 'fifine', 'microphone', ['FIFINE Microphone', 'FIFINE USB Microphone'],
      [black, white], 'Карточка для выхода на наушники у USB-микрофона. Выбрать цвет можно правым кликом по выходу в трее.'),
    family(14, 'monitor', 'desktop', ['Студийный монитор', 'Акустическая колонка'],
      [black], 'Универсальная колонка для аудиовыходов без собственной модели в TrayPods.'),
  ];
}
