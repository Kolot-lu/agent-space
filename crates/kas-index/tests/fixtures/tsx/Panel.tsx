import { Button } from "./Button";

/** Card that hosts a button. */
export const Panel = (props: { title: string }) => {
  return (
    <section>
      <h1>{props.title}</h1>
      <Button label="ok" />
    </section>
  );
};
