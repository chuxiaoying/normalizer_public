interface Ticket<T> {
    default boolean valid(int value) { return value > 0; }
}

final class SubmittedTicket implements Ticket<String> {}

class TicketCode {
    static boolean readValid(Ticket<String> ticket) {
        return ticket.valid(10);
    }

    static boolean readValid(int value) {
        Ticket<String> ticket = new SubmittedTicket();
        return ticket.valid(value);
    }
}
