class Message { int id; String memo; }

class Review {
    static boolean read() {
        Message[] messages;
        /* @normalizer-ir messages = from message as m order by m.id yield { id: m.id, memo: m.memo } */
        if (messages.length == 0) return true;
        Message row = messages[0];
        return row != null;
    }
}
