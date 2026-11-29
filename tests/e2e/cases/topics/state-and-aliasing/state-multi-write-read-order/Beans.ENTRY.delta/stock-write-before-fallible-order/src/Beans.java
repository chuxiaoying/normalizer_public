import normalizer.intrinsics.N;

class Beans {
    static final Beans ENTRY = new Beans(new Orders());
    @N.External final Orders orders;
    @N.EntryState int balance;

    Beans(Orders orders) { this.orders = orders; }

    int delta(int units) {
        int next = balance - units;
        balance = next;
        int ticket = orders.create(units, next);
        return ticket;
    }
}

class Orders {
    native int create(int units, int stock) throws Refused;
}
class Refused extends RuntimeException {}
