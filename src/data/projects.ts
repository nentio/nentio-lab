// The projects the Projects page lists, as the "P1 · Directory" design shows a small
// collection: by name, each with what it is for, how far along it is, and where it lives.
// Stages and update months are read from each repository; revise them as the work moves.

export type Stage = 'Sketch' | 'Prototype' | 'In development' | 'In use' | 'Maintained' | 'Retired';

export interface Project {
  name: string;
  /** What it is for, in a sentence or two. */
  purpose: string;
  kind: 'Application' | 'Library' | 'Tool' | 'Instrument' | 'Dataset' | 'Simulation' | 'Language';
  stage: Stage;
  /** Month of the latest change, as shown: "Dec 2026". */
  updated: string;
  /** Where it lives, in the order shown. */
  links: { label: string; href: string }[];
  /** The project's drawn sign, where the design gives it one. */
  sign?: 'rinee' | 'rin';
}

export const projects: Project[] = [
  {
    name: 'Rinee',
    purpose:
      'A document editor built around its own language and compiler: syntax appears only around the caret, and documents export to PDF.',
    kind: 'Application',
    stage: 'In development',
    updated: 'Dec 2026',
    links: [
      { label: 'Download', href: 'https://github.com/w3lt/rinee/releases/latest' },
      { label: 'Source', href: 'https://github.com/w3lt/rinee' },
    ],
    sign: 'rinee',
  },
  {
    name: 'Rin',
    purpose:
      'Runs a team of AI agents on your own machine: one config file, one command, one container per agent.',
    kind: 'Application',
    stage: 'In development',
    updated: 'Nov 2026',
    links: [
      { label: 'Documentation', href: 'https://rin.nent.io/' },
      { label: 'Download', href: 'https://github.com/w3lt/rin/releases/latest' },
      { label: 'Source', href: 'https://github.com/w3lt/rin' },
    ],
    sign: 'rin',
  },
  {
    name: 'Rinora',
    purpose: 'A desktop application, just begun.',
    kind: 'Application',
    stage: 'Sketch',
    updated: 'Dec 2026',
    links: [{ label: 'Source', href: 'https://github.com/nentio/rinora' }],
  },
  {
    name: 'Rintria',
    purpose: 'A desktop application, just begun.',
    kind: 'Application',
    stage: 'Sketch',
    updated: 'Dec 2026',
    links: [{ label: 'Source', href: 'https://github.com/nentio/rintria' }],
  },
];
