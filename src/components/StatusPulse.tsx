import { motion } from "framer-motion";

interface StatusPulseProps {
  online: boolean;
  size?: number;
}

export default function StatusPulse({ online, size = 8 }: StatusPulseProps) {
  return (
    <span
      title={online ? "online" : "offline"}
      style={{ position: "relative", display: "inline-flex", alignItems: "center", justifyContent: "center" }}
    >
      {online && (
        <motion.span
          style={{
            position: "absolute",
            width: size,
            height: size,
            borderRadius: "50%",
            background: "var(--success)",
          }}
          animate={{
            scale: [1, 2.2],
            opacity: [0.5, 0],
          }}
          transition={{
            duration: 2,
            repeat: Infinity,
            ease: "easeOut",
          }}
        />
      )}
      <span
        style={{
          width: size,
          height: size,
          borderRadius: "50%",
          background: online ? "var(--success)" : "var(--text-muted)",
          position: "relative",
          zIndex: 1,
        }}
      />
    </span>
  );
}
