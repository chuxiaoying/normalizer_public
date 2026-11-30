class Ticket {
    Object assignedTo;
}

class ObjectDemo {
    static int run(int x) {
        Ticket ticket = new Ticket();
        Ticket alias = ticket;
        return alias.assignedTo == null ? x : -1;
    }
}
