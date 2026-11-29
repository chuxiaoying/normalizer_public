class TicketCode {
    static int readValid(boolean selected) {
        return selected ? (3 << 2) : 1;
    }
}
