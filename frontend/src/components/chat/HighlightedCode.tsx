import { Highlight, themes } from 'prism-react-renderer';

// ─── Custom Theme (Aether Drift) ──────────────────────────────────────────
// Based on One Dark, tuned to match Aether Drift's elevated surface aesthetic.

const aetherTheme = {
  ...themes.oneDark,
  plain: {
    ...themes.oneDark.plain,
    backgroundColor: 'rgb(var(--bg-elevated))',
    color: 'rgb(var(--text-message))',
  },
};

/** A fenced code block coloured for its language. */
export default function HighlightedCode({ language, code }: { language: string; code: string }) {
  return (
    <Highlight theme={aetherTheme} code={code} language={language}>
      {({ style, tokens, getLineProps, getTokenProps }) => (
        <pre
          className="mt-1 rounded border border-white/[0.06] text-[0.875rem] leading-[1.125rem] font-mono overflow-x-auto"
          style={{ ...style, padding: '0.625rem 0.75rem', margin: 0 }}
        >
          {tokens.map((line, i) => {
            const lineProps = getLineProps({ line });
            return (
              <div key={i} {...lineProps} style={{ ...lineProps.style, minHeight: '1.125rem' }}>
                {line.map((token, key) => (
                  <span key={key} {...getTokenProps({ token })} />
                ))}
              </div>
            );
          })}
        </pre>
      )}
    </Highlight>
  );
}
