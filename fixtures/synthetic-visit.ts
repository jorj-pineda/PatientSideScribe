import type { SampleVisit } from "../src/visit";

// Entirely fictional. The condition and the medicine do not exist.
export const syntheticVisit: SampleVisit = {
  title: { en: "Follow-up visit", es: "Consulta de seguimiento" },
  clinicianName: { en: "Dr. Example", es: "Dr. Ejemplo" },
  date: "2030-01-15",
  durationSeconds: 96,
  segments: [
    {
      startSeconds: 0,
      speaker: "clinician",
      text: {
        en: "Hello, Pat Placeholder. How has the pretend hiccup syndrome been since last time?",
        es: "Hola, Pat Placeholder. ¿Cómo ha estado el síndrome de hipo imaginario desde la última vez?",
      },
    },
    {
      startSeconds: 9,
      speaker: "patient",
      text: {
        en: "Better. I had it twice this week, and I did not have any at night.",
        es: "Mejor. Lo tuve dos veces esta semana y no tuve nada por la noche.",
      },
    },
    {
      startSeconds: 21,
      speaker: "clinician",
      text: {
        en: "Good. Are you still taking two units of Examplamine each morning?",
        es: "Bien. ¿Sigue tomando dos unidades de Ejemplamina cada mañana?",
      },
    },
    {
      startSeconds: 30,
      speaker: "patient",
      text: {
        en: "Yes, two units with breakfast. I have not missed a day.",
        es: "Sí, dos unidades con el desayuno. No he olvidado ningún día.",
      },
    },
    {
      startSeconds: 41,
      speaker: "clinician",
      text: {
        en: "Let’s change that to one unit each morning. Do not take the second unit.",
        es: "Vamos a cambiarlo a una unidad cada mañana. No tome la segunda unidad.",
      },
    },
    {
      startSeconds: 54,
      speaker: "patient",
      text: {
        en: "One unit, starting tomorrow. Should I keep my hiccup diary?",
        es: "Una unidad, a partir de mañana. ¿Debo seguir con mi diario de hipo?",
      },
    },
    {
      startSeconds: 66,
      speaker: "clinician",
      text: {
        en: "Yes, please bring the diary to your next visit in three weeks.",
        es: "Sí, traiga el diario a su próxima consulta en tres semanas.",
      },
    },
    {
      startSeconds: 79,
      speaker: "patient",
      text: {
        en: "Three weeks, with the diary. Thank you.",
        es: "En tres semanas, con el diario. Gracias.",
      },
    },
  ],
};
