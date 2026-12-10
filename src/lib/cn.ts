import { clsx, type ClassValue } from "clsx";
import { extendTailwindMerge } from "tailwind-merge";

const sizes = [
  "11",
  "12",
  "13",
  "14",
  "15",
  "16",
  "17",
  "18",
  "20",
  "22",
  "24",
  "26",
  "30",
  "32",
  "36",
];

const twMerge = extendTailwindMerge({
  extend: { classGroups: { "font-size": [{ text: sizes }] } },
});

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}
