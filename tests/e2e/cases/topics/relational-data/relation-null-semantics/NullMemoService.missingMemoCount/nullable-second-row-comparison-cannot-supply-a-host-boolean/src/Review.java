import normalizer.intrinsics.N;

class Message { int id; @N.Nullable String memo; }
class Label { int id; String status; }

class Review {
    static boolean read() {
        Message[] messages;
        /* @normalizer-ir messages = from message as m order by m.id yield { id: m.id, memo: m.memo } */
        if (messages.length <= 1) return false;
        @N.Nullable String selected = messages[1].memo;
        Label[] labels;
        /* @normalizer-ir labels = from label as l yield { id: l.id, status: l.status } */
        boolean accepted;
        /* @normalizer-ir accepted = first from labels as l
           order by l.id yield l.status == selected else false */
        return accepted;
    }
}
