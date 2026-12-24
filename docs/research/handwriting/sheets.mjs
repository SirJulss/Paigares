// Writes the task sheets as LaTeX: `node sheets.mjs > sheets.tex && pdflatex sheets.tex`.
import { readFileSync } from 'node:fs';
const sheets = JSON.parse(readFileSync(new URL('sheets.json', import.meta.url), 'utf8'));
const special = { '\\': '\\textbackslash{}', '{': '\\{', '}': '\\}', '#': '\\#', $: '\\$', '%': '\\%', '&': '\\&', _: '\\_', '<': '\\textless{}', '>': '\\textgreater{}', '"': '\\textquotedbl{}', "'": '\\textquotesingle{}', '~': '\\textasciitilde{}', '^': '\\textasciicircum{}' };
const code = (t) => `\\texttt{${[...t].map((c) => special[c] ?? c).join('')}}`;
// Text outside of $...$ keeps its percent signs.
const text = (t) => t.split(/(\$[^$]*\$)/).map((p, i) => (i % 2 ? p : p.replace(/[%#&_]/g, '\\$&'))).join('');
const show = { text, code, solve: text, formula: (t) => `$\\displaystyle ${t}$` };
const out = [String.raw`\documentclass[11pt,a4paper]{article}
\usepackage[T1]{fontenc}\usepackage[utf8]{inputenc}\usepackage{lmodern,textcomp,amsmath,amssymb}
\setlength{\parindent}{0pt}\setlength{\parskip}{6pt}
\newcommand{\zeile}[2]{\par\vspace{7pt}\noindent\makebox[9mm][r]{#1}\hspace{4mm}\begin{minipage}[t]{150mm}\raggedright #2\end{minipage}\par}
\DeclareUnicodeCharacter{20AC}{\texteuro}
\DeclareUnicodeCharacter{201E}{\quotedblbase}\DeclareUnicodeCharacter{201C}{\textquotedblleft}
\usepackage[margin=22mm]{geometry}\pagestyle{empty}
\begin{document}\frenchspacing
{\LARGE\bfseries Schriftproben für Paigares}\par\medskip
Acht kurze Blätter aus deinen Fächern. Du kannst nach jedem Blatt aufhören, auch eines hilft schon.
\subsection*{So geht es}
\begin{enumerate}\setlength{\itemsep}{3pt}
\item Leg in Paigares den Kurs \textbf{Schriftproben} an und schreib dort nur diese Aufgaben hinein.
\item Nimm für jedes Blatt eine neue Vorlesung.
\item Schreib jede Zeile einzeln, ohne die Nummer davor, und lass etwas Platz zur nächsten.
\item Schreib so schnell und so unordentlich wie in einer echten Vorlesung. Verschrieben? Radieren und neu, wie sonst auch.
\item \textbf{Abschreiben:} Hier musst du nichts korrigieren, der richtige Text steht ja auf dem Blatt.
\item \textbf{Lösen:} Hier kenne ich deine Antwort nicht. Öffne danach die Reinschrift und berichtige, was falsch gelesen wurde. Was du stehen lässt, zähle ich als richtig gelesen. Bei unsicheren Zeilen drückst du „Stimmt so“, wenn sie stimmen.
\end{enumerate}
\subsection*{Danach}
Paigares schließen und im Terminal:\par\smallskip
\texttt{paigares-next -{}-samples \textasciitilde/schriftproben.zip -{}-course Schriftproben}\par\smallskip
Die Datei liegt dann in deinem persönlichen Ordner. Darin steckt nur dieser Kurs, ohne Uhrzeiten und Stiftdruck. Häng sie hier im Chat an.`];
for (const [n, s] of sheets.entries()) {
  const part = (solve) =>
    s.items
      .map(([kind, t], i) => [kind, `\\zeile{${i + 1}}{${show[kind](t)}}`])
      .filter(([kind]) => (kind === 'solve') === solve)
      .map(([, l]) => l)
      .join('\n');
  out.push(`\\newpage\n{\\Large\\bfseries Blatt ${n + 1}: ${s.title}}
\\subsection*{Abschreiben}\n${part(false)}
\\subsection*{Lösen}\n${part(true)}`);
}
out.push('\\end{document}');
console.log(out.join('\n'));
