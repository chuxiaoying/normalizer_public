interface Arrival {
    int itemId();
}

class ConfirmedArrival implements Arrival {
    int id;
    public int itemId() { return id; }
}

class Batch {
    static int countArrivals(ConfirmedArrival[] arrivals) {
        return arrivals.length;
    }
}
