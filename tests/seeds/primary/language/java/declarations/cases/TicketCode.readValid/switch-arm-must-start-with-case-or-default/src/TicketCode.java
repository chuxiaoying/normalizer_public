class TicketCode {
    static int readValid(int value) { return value; }
    static int unused(int kind) { return switch (kind) { unknown -> 1; }; }
}
