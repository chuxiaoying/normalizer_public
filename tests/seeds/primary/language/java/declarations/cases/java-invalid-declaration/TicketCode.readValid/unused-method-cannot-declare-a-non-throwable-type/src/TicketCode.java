class NotAnException {}

class TicketCode {
    static int readValid(int value) { return value; }
    static int unrelated() throws NotAnException { return 0; }
}
