# The words of the tutorial

This file holds every word the "promote a glossary" tutorial shows.
Change the words here. Do not change the code.

How the file works:

- A line that starts with `## ` starts one card. The name after it is the
  id of the card. Do not change an id, and do not change the order.
- `title:` is the heading of the card.
- `do:` is the line that tells the person what to click or type.
- `help:` is the text on the button that does the step for the person.
- `button:` is the text on the main button of the start window.
- Every other line is a paragraph. Put an empty line between paragraphs.
- Text above the first `## ` line, such as this text, is not shown.

Write the words in ASD-STE100, Simplified Technical English. Use short
sentences. Use the active voice. Give one instruction in one sentence. Use
the same word for the same thing each time.

To see a change: save this file, then load the page again in the browser.
That works when Conexus runs from source (`cargo run`). An installed copy
of Conexus has these words built in, so it shows them after the next build.

## start` to the end)

## start
title: Tutorial: promote a glossary
button: Start

A promotion makes a glossary ready for software. In the picture, the glossary gets a crown.

You do each step yourself on a practice glossary of car parts. Your glossaries stay the same.

You can stop at any time. To come back, click Tutorial at the bottom of the bar on the left.

## glossary
title: This is a glossary

A glossary is a list of terms. Each term has a word and a definition.

The definition tells people what the word means in your project.

In Conexus, a glossary is the simplest type of list.

## beyond
title: When a glossary is not sufficient

A glossary is good for people. Software needs more: a name for each term that does not change.

SKOS is a web standard for lists of terms. It gives each term a permanent name.

To promote a glossary is to change it to SKOS. Conexus calls a SKOS list a controlled vocabulary.

## practice
title: Your practice glossary

This is Practice: Car parts. Each row is one term.

Two terms have a problem. The tutorial put the problems there, so that you can correct them.

## open
title: Open the preview
do: Click Promote.

Each glossary has a Promote button.

The button opens a preview. The preview shows the result before you change the glossary.

## namespace
title: Give the list a web address
do: Type https://example.com/vocab/car/
help: Type it for me

On the web, each term needs an address. The namespace is the web address of the list, and the address of each term starts with it.

A namespace starts with http:// or https:// and ends with / or #.

Select the namespace carefully. You cannot change it after the promotion.

## prefix
title: Give the list a short name
do: Change the prefix to car.
help: Type it for me

The prefix is a short name that replaces the long namespace.

Example: with the prefix car, the term Engine gets the code car.engine. The Notation column shows each code.

Conexus made the prefix practice_car_parts from the name of the list. A short prefix is easier to read.

## problems
title: Find the two problems

A concept id is the permanent name of a term. Conexus makes each concept id from the word.

The red lines show two problems. Spare tire and Spare-tire have the same concept id. The concept id for 4 wheel drive starts with a digit, but it must start with a letter.

You cannot click Promote while a problem stays.

## fix
title: Correct the concept ids
do: In the row Spare-tire, type spare_tire_2. In the row 4 wheel drive, type four_wheel_drive.
help: Correct them for me

A red border shows each concept id that has a problem. You can type a new concept id in the box.

Three boxes are red, but you change only two. When Spare-tire has its own concept id, Spare tire is correct too.

## promote
title: Promote the glossary
do: Click Promote.

The green line tells you that nothing blocks this promotion.

You cannot undo a promotion. Before you promote one of your glossaries, read each concept id again.

## promoted
title: The glossary has its crown

The list is now a controlled vocabulary. Find it below Controlled vocabularies in the bar on the left.

Each term now shows its code below the word, such as car.engine. Software uses this code.

Nothing is lost. Each term keeps its word, its definition and its status.

## export
title: Take the list to other tools

Other SKOS tools can read your list from a file.

Click Export SKOS when you want the file. You do not need the file for this tutorial.

## done
title: You promoted a glossary

For one of your glossaries, do the same steps:

1. Click Promote in the glossary.

2. Type the namespace and the prefix.

3. Correct each problem.

4. Click Promote.

To delete the practice list, click the three dots at the top right, then Delete this system.

## paused
title: The tutorial is paused

You left the practice list. Click Back to the tutorial to continue from the same step.

## ended
title: The tutorial is closed. The practice list is still in the bar on the left.
