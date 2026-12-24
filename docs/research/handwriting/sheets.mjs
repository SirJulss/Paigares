// Writes the task sheets as LaTeX: `node sheets.mjs > sheets.tex && pdflatex sheets.tex`.
// Landscape pages: as PDF slides in Paigares each one sits on top of a page with room to write below.
import { readFileSync } from 'node:fs';
const sheets = JSON.parse(readFileSync(new URL('sheets.json', import.meta.url), 'utf8'));
const special = { '\\': '\\textbackslash{}', '{': '\\{', '}': '\\}', '#': '\\#', $: '\\$', '%': '\\%', '&': '\\&', _: '\\_', '<': '\\textless{}', '>': '\\textgreater{}', '"': '\\textquotedbl{}', "'": '\\textquotesingle{}', '~': '\\textasciitilde{}', '^': '\\textasciicircum{}' };
const code = (t) => `\\texttt{${[...t].map((c) => special[c] ?? c).join('')}}`;
// Text outside of $...$ keeps its percent signs.
const text = (t) => t.split(/(\$[^$]*\$)/).map((p, i) => (i % 2 ? p : p.replace(/[%#&_]/g, '\\$&'))).join('');
const show = { text, code, solve: text, formula: (t) => `$\\displaystyle ${t}$` };
const out = [String.raw`\documentclass[11pt]{article}
\usepackage[T1]{fontenc}\usepackage[utf8]{inputenc}\usepackage{lmodern,textcomp,amsmath,amssymb}
\setlength{\parindent}{0pt}\setlength{\parskip}{6pt}
\newcommand{\zeile}[2]{\par\vspace{5pt}\noindent\makebox[9mm][r]{#1}\hspace{4mm}\begin{minipage}[t]{150mm}\raggedright #2\end{minipage}\par}
\DeclareUnicodeCharacter{20AC}{\texteuro}
\DeclareUnicodeCharacter{201E}{\quotedblbase}\DeclareUnicodeCharacter{201C}{\textquotedblleft}
\usepackage[paperwidth=210mm,paperheight=105mm,hmargin=16mm,vmargin=9mm]{geometry}\pagestyle{empty}
\begin{document}\frenchspacing
{\Large\bfseries Schriftproben für Paigares}\par
Acht kurze Blätter aus deinen Fächern, je drei Seiten. Du kannst jederzeit aufhören, auch ein Blatt hilft schon.
\begin{itemize}\setlength{\itemsep}{1pt}
\item Schreib auf das freie Papier unter den Aufgaben, jede Zeile einzeln und ohne ihre Nummer. Lass etwas Platz dazwischen.
\item Schreib so schnell und so unordentlich wie in einer echten Vorlesung. Verschrieben? Radieren und neu.
\item \textbf{Abschreiben:} Hier musst du nichts korrigieren, der richtige Text steht ja auf dem Blatt.
\item \textbf{Lösen:} Berichtige danach in der Reinschrift, was falsch gelesen wurde. Was du stehen lässt, zähle ich als richtig. Bei unsicheren Zeilen drückst du „Stimmt so“, wenn sie stimmen.
\end{itemize}
Wenn du fertig bist, schließ Paigares und gib im Terminal ein:\par
\texttt{paigares-next -{}-samples \textasciitilde/schriftproben.zip -{}-course Schriftproben}\par
Die Datei liegt dann in deinem persönlichen Ordner. Darin steckt nur dieser Kurs, ohne Uhrzeiten und Stiftdruck.`];
for (const [n, s] of sheets.entries()) {
  const lines = s.items.map(([kind, t], i) => `\\zeile{${i + 1}}{${show[kind](t)}}`);
  // Twelve lines to copy on two pages, the three to solve on a third.
  for (const [from, to, what] of [[0, 6, 'Abschreiben'], [6, 12, 'Abschreiben'], [12, 15, 'Lösen']])
    out.push(`\\newpage\n{\\large\\bfseries Blatt ${n + 1}: ${s.title}}\\hfill ${what}\\par\n${lines.slice(from, to).join('\n')}`);
}
out.push('\\end{document}');
console.log(out.join('\n'));
