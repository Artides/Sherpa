# 1. Verdetto
2026-12-11 · revisione indipendente del piano di sviluppo di sherpa. Dettagli: `2-agenti.md`, `3-piano-rivisto.md`, `4-decisioni.md`, `5-scoring.md`, `6-spec-brief.md`.

1. **Il flusso spec-driven è fattibile** sul motore di oggi, con modifiche note. Nessuna esecuzione reale è però mai arrivata in fondo: è la prima prova da fare (E0, M7).
2. **Il flusso code-driven è un'ipotesi, non un fatto.** Che un IR ricostruito da intento e scenari sia fedele al codice scritto a mano lo dice solo E1 (M8): 10 + 10 modifiche, go a ≥ 80%, no-go sotto 60%.
3. **"IR valutato solo dall'AI" oggi non è vero nel codice**: senza approvazione umana non si congela (`freeze.ts:88-89`). Il piano propone: nessuno legge né scrive l'IR; la persona firma il comportamento reso in parole; il freeze lo attesta una policy, attivata per classi dopo una fase di prova. **Serve la tua risposta prima di M6** (domanda 1).
4. **Rischio principale: circolarità.** Chi scrive gli scenari non deve vedere il codice, o l'IR ne copia anche i bug. Il piano isola i contesti e lo misura con bug seminati.
5. **Secondo rischio: i giudici AI non sono misurati** (3 casi di eval per 7 ruoli). Prima di togliere la persona: suite di 40 difetti, 20 IR sani, stabilità su tre letture (M9).
6. **Terzo rischio: determinismo a freddo con il modello economico.** Prova: 15 rigenerazioni, ≥ 12 giuste al primo colpo; altrimenti si sale di fascia.
7. **Oggi chiunque, anche un agente, può approvare a nome di una persona** (`--by` è testo libero). Il piano introduce firme SSH e ruoli.
8. **Il codice a mano** entra con una scala: modifica solo visiva, backport nell'IR, codice dell'esperto come seme, unit di proprietà con scadenza. Il seme è una tua decisione (domanda 6).
9. **Il layer di piattaforma "a partial class"** si riduce a port opzionali e hook neutri dichiarati nell'IR senza nomi di piattaforma; arriva tardi (M14), non serve a E1.
10. **Che cosa cambia:** dieci milestone sottili (M6a–M15), le ipotesi più rischiose per prime, ognuna con stop.
11. **Costo stimato, non misurato:** $156–272 in modelli, 59 ore tue, 18–24 settimane; a regime $1.3–3.8 e 5–10 minuti per modifica.
12. **Scoring:** 5 su tutti e sei gli assi da entrambi i valutatori, al giro 7, sul testo definitivo. Dice che sulla carta non resta nulla da correggere, non che gli esperimenti riusciranno.
