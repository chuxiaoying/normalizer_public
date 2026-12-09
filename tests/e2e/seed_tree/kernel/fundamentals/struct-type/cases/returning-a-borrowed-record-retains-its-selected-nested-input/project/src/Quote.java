class Ticket {
    final int points;
    Ticket(int points) { this.points = points; }
}

class Holder {
    final Ticket item;
    Holder(Ticket item) { this.item = item; }
}

class Quote {
    static Holder read(Holder left, Holder right, boolean choose) {
        return choose ? left : right;
    }
}
