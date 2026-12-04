class Receipt {}

class TicketCode {
    static boolean readValid(int value) {
        return value instanceof Receipt;
    }
}
