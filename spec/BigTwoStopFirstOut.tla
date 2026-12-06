------------------------- MODULE BigTwoStopFirstOut -------------------------
\* Configuration wrapper for BigTwo with StopOnFirstOut = TRUE: the hand stops
\* as soon as the first player empties their hand, and the other three seats
\* are ranked by cards left (fewest first, ties broken by lower seat number).
EXTENDS BigTwo
==============================================================================
