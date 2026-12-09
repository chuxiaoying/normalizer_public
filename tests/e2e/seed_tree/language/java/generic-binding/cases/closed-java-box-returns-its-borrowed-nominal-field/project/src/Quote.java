class Box<T> {
    final T item;

    Box(T item) { this.item = item; }
}

class Ticket {
    final int points;

    Ticket(int points) { this.points = points; }
}

class Quote {
    static Box<Ticket> read(Box<String> textBox, Box<Ticket> ticketBox) {
        return ticketBox;
    }
}
