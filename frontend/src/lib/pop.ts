/** Plays the spring "pop" on a control the user just toggled (and only then, not when it first renders). */
export function pop(el: HTMLElement) {
  el.classList.remove('pop')
  void el.offsetWidth // restart the animation if it is still running
  el.classList.add('pop')
  el.addEventListener('animationend', () => el.classList.remove('pop'), { once: true })
}
