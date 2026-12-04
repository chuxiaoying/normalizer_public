class Message { int id; String memo; }

class Review {
    static boolean read() {
        Message[] messages;
        /* @normalizer-ir messages = from message as m order by m.id yield { id: m.id, memo: m.memo } */
        String selected = messages.length == 0 ? "missing" : messages[0].memo;
        return selected == null;
    }
}
