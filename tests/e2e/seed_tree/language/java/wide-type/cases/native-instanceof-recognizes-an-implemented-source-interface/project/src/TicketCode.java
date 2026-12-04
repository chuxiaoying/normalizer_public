interface Ticket { boolean valid(); }

class DayTicket implements Ticket { public boolean valid() { return true; } }

class TicketCode {
    static boolean readValid(int value) {
        DayTicket ticket = new DayTicket();
        return ticket instanceof Ticket;
    }
}
