class TicketCode {
    static int readValid(int value) {
        int normalized = value;
        assert (++normalized) > 0;
        return normalized;
    }
}
