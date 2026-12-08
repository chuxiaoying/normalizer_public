class TicketCode {
    static int readValid(int value) {
        throw new IllegalArgumentException(message());
    }

    static String message() {
        return "selection unavailable";
    }
}
