import { useId } from "react";

export function PassphraseField({
  name,
  label,
  hint,
  autoComplete,
  autoFocus,
}: {
  name: string;
  label: string;
  hint?: string;
  autoComplete: "new-password" | "current-password";
  autoFocus?: boolean;
}) {
  const id = useId();
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <input
        id={id}
        name={name}
        type="password"
        autoComplete={autoComplete}
        autoFocus={autoFocus}
        aria-describedby={hint && `${id}-hint`}
      />
      {hint && (
        <p id={`${id}-hint`} className="secondary">
          {hint}
        </p>
      )}
    </div>
  );
}

/** Reads the fields and empties them, so no passphrase stays on screen. */
export function takeSecrets<const Names extends readonly string[]>(
  form: HTMLFormElement,
  names: Names,
): { [Index in keyof Names]: string } {
  return names.map((name) => {
    const field = form.elements.namedItem(name);
    if (!(field instanceof HTMLInputElement)) return "";
    const { value } = field;
    field.value = "";
    return value;
  }) as { [Index in keyof Names]: string };
}
