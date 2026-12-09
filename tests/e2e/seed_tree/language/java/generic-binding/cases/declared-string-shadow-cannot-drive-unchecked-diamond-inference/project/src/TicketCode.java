class String {}

class Cover<T> {
    final T body;
    Cover(T body) { this.body = body; }
}

class TicketCode {
    static int rate(String value) { return 2; }
    static int rate(java.lang.String value) { return 9; }

    static int readValid(int value) {
        var cover = new Cover<>(new String());
        return value + rate(cover.body);
    }
}
