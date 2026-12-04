import normalizer.intrinsics.N;

class Message { int id; @N.Nullable String memo; }
class Label { int id; String status; }

class Review {
    static boolean read() {
        // Each table is ordered by its unique id when selecting its first row.
        Message[] messages;
        /* @normalizer-ir messages = from message as m yield { id: m.id, memo: m.memo } */
        @N.Nullable String selected;
        /* @normalizer-ir selected = first from messages as m
           order by m.id yield m.memo else "missing" */

        Label[] labels;
        /* @normalizer-ir labels = from label as l yield { id: l.id, status: l.status } */
        boolean accepted;
        /* @normalizer-ir accepted = first from labels as l
           order by l.id yield selected == selected else false */
        return accepted;
    }
}
