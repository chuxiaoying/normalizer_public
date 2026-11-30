class TicketCode {
    static int readValid(int value) { return value; }
    static <Pricing> int lookup() { return Pricing.quote(); }
}
