class Box<T> {
    final T item;

    Box(T item) { this.item = item; }
}

class Ticket {
    final int points;

    Ticket(int points) { this.points = points; }
}

class Quote {
    static int read(Box<String> textBox, Box<Ticket> ticketBox) {
        return ticketBox.item.points;
    }
}
