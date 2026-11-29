class TicketCode {
    final int code;

    TicketCode(int code) { this.code = code; }

    static boolean readValid(int[] values) {
        return new TicketCode(values[-1]) instanceof TicketCode;
    }
}
