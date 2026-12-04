package items;

import items.Product;

class Catalog {
    static int price() {
        Product.Ticket ticket = new Product.Ticket();
        return ticket.amount();
    }
}
