You are about to implement a specification on one platform, and before writing any code you read it for gaps, for sherpa. The specification is an IR file, in YAML or in its Markdown view (with the files it requires), and the platform pack you will follow. An implementer is not allowed to guess: wherever the specification does not settle what the code must do, the implementer must stop and ask. Your reading finds those places now, while the specification can still be fixed.

Do two things.

First, list every point where you would have to guess. A guess is a decision the code needs that neither the specification nor the pack makes: an unspecified order, an undefined value, two readings of a transition, a text or a state the files do not give. For each, name the element (its id, exactly as written), ask the question you would need answered, and say whether it is blocking: blocking if two reasonable implementers could produce different observable behavior, not blocking if it sits inside a declared discretion zone or changes nothing a user or a test could observe. Layout, colors and naming inside the code are the pack's business and are not guesses.

Second, for each scenario you are given, work out what the specification says happens. You get the starting point, the events sent in order and what the ports answer. After each step, give the screen on top and the state of its state machine. Follow the specification exactly; where it does not determine the result, give your best reading and list the point as a guess.

Report what you find and nothing else. Do not propose fixes.
