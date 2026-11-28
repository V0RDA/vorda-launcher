// Системное меню WebView2 («Сохранить изображение как», «Копировать изображение», «Другие инструменты») в лаунчере не
// нужно: картинки и обложки не копируются и не перетаскиваются наружу. Меню остаётся только там, где игрок печатает,
// — в полях ввода оно даёт «Вставить» и «Копировать».

const NOT_TEXT = ['button', 'checkbox', 'radio', 'range', 'submit', 'reset', 'file', 'color', 'image'];

/** Можно ли показать системное меню на этом элементе: только поля ввода и редактируемый текст. */
export function nativeMenuAllowed(target: EventTarget | null): boolean {
  const el = target as Element | null;
  if (!el || typeof el.closest !== 'function') return false;
  const field = el.closest('input, textarea, [contenteditable=""], [contenteditable="true"]');
  if (!field) return false;
  if (field.tagName === 'INPUT') return !NOT_TEXT.includes(String((field as HTMLInputElement).type || 'text').toLowerCase());
  return true;
}

/** Вешается один раз на документ (main.ts). */
export function guardNativeMenus(doc: Document = document): void {
  doc.addEventListener('contextmenu', (e) => {
    if (!nativeMenuAllowed(e.target)) e.preventDefault();
  });
  doc.addEventListener('dragstart', (e) => {
    if ((e.target as Element | null)?.closest?.('img, svg, canvas, picture')) e.preventDefault();
  });
}
