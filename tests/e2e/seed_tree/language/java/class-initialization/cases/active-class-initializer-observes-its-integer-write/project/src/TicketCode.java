class TicketCode {
    static int repairs;
    static {
        repairs = 5;
        if (repairs == 5) throw new IllegalStateException();
    }

    static int readValid(int value) {
        return value;
    }
}
