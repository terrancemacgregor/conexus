# SKOS-Thes

[[home]]

SKOS already lets us say two ideas are connected. SKOS-Thes adds three extra kinds of connection: "is a kind of", "is a part of", and "is one example of". Spec: [SKOS-Thes](https://www.dublincore.org/specifications/skos-thes/).

Local copies: [[skos-thes.html]] and [[skos-thes-documentation.html]] for reading, and [[skos-thes.ttl]], [[skos-thes.rdf]], and [[skos-thes.nt]] for computers.

The basic SKOS fields are in [[skos-2009]]. [[iso-25964]] is a different standard for thesauri. Picture of the boxes: [[skos-vs-skos-thes]]. How the spec files fit: [[skos-thes-architecture]].

## broaderGeneric

This means "is a kind of". A sedan is a kind of car, so Sedan points at Car.

## broaderPartitive

This means "is a part of". An engine is a part of a car, so Engine points at Car.

## broaderInstantial

This means "is one example of". This Ford Mustang is one car, so that one car points at Car.
