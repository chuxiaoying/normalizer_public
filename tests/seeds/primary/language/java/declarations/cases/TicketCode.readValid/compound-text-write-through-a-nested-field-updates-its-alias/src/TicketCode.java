class Caption {
    String text = "order";
}

class Ticket {
    Caption caption;
    Ticket(Caption caption) { this.caption = caption; }
}

class TicketCode {
    static String readValid(boolean priority) {
        Caption shared = new Caption();
        Ticket ticket = new Ticket(shared);
        ticket.caption.text += priority ? " priority" : " standard";
        return shared.text;
    }
}
