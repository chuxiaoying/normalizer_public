class Ticket {
    String code;
    Ticket(String code) { this.code = code; }
}

record Audit(String code) {
    public String format() { return this.code + "!"; }
}

class Calculator {
    static String summarize(int value) {
        Ticket ticket = new Ticket("ticket");
        Audit audit = new Audit("log");
        return ticket.code + audit.format();
    }
}
