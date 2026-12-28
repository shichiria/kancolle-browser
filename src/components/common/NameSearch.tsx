import "./NameSearch.css";

interface NameSearchProps {
  value: string;
  onChange: (value: string) => void;
  placeholder: string;
}

/** Search box of a list. Escape clears it. */
export function NameSearch({ value, onChange, placeholder }: NameSearchProps) {
  return (
    <input
      type="search"
      className="name-search"
      value={value}
      placeholder={placeholder}
      aria-label={placeholder}
      onChange={(event) => onChange(event.target.value)}
      onKeyDown={(event) => {
        if (event.key === "Escape") onChange("");
      }}
    />
  );
}
