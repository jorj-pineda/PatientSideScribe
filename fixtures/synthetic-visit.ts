import type { SampleVisit } from "../src/visit";
import visit from "./synthetic-visit.json";

// Entirely fictional. The condition and the medicine do not exist.
// Rust embeds the same JSON file and checks its shape in tests.
export const syntheticVisit = visit as SampleVisit;
