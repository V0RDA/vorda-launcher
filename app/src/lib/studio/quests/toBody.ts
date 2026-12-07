// Окна модуля переносятся в <body>: у предков Студии есть transform/filter, и `position: fixed`
// иначе считается от них — окно уезжает и обрезается.
export function toBody(node: HTMLElement) {
  document.body.append(node);
  return {
    destroy() {
      node.remove();
    },
  };
}
