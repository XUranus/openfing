export default function GlowBackground() {
  return (
    <div
      aria-hidden="true"
      style={{
        position: "fixed",
        inset: 0,
        zIndex: 0,
        pointerEvents: "none",
        background:
          "radial-gradient(ellipse 600px 400px at 20% 20%, rgba(91, 91, 246, 0.04), transparent), " +
          "radial-gradient(ellipse 500px 400px at 80% 80%, rgba(91, 91, 246, 0.03), transparent)",
      }}
    />
  );
}
