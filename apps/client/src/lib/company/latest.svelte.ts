/**
 * The answer to the last question of a component. The answer before stays until the next one is ready, so the
 * page does not jump. It must be created while the component starts.
 */
export class Latest<Question, Answer> {
  /** The last answer that arrived. It can be behind the question. */
  answer = $state.raw<Answer>();
  /** The last question has no answer because of an error. */
  isBroken = $state(false);
  #tries = $state(0);

  /**
   * @param question - What to ask now. A new object asks again.
   * @param ask - Finds the answer.
   * @param onchange - Runs just before a new answer shows, or without an answer after an error.
   */
  constructor(
    question: () => Question,
    ask: (question: Question) => Promise<Answer>,
    onchange: (answer?: Answer) => void,
  ) {
    const next = $derived({ question: question(), tries: this.#tries });
    $effect(() => {
      let isOld = false;
      ask(next.question).then(
        (answer) => {
          if (isOld) return;
          onchange(answer);
          this.answer = answer;
          this.isBroken = false;
        },
        (error: unknown) => {
          console.error(error);
          if (isOld) return;
          onchange();
          this.isBroken = true;
        },
      );
      return () => {
        isOld = true;
      };
    });
  }

  /** Asks the last question again. */
  retry(): void {
    this.#tries += 1;
  }
}
