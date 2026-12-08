class Product<T> { T label; Product(T label) { this.label = label; } Product(Product<T> peer, T label) { peer.label = label; this.label = label; } }
class TicketCode { static int readValid(int value) { Product<String> peer = new Product<String>("old"); new Product<String>(peer, "new"); return peer.label == "new" ? value + 1 : value; } }
