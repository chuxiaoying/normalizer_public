class Route {
    final int surcharge;
    Route(int surcharge) { this.surcharge = surcharge; }
    int cost(int units) { return units * 2 + surcharge; }
}
class Dock {
    final Route route;
    Dock(Route route) { this.route = route; }
}
class Desk {
    final Dock dock;
    Desk(Dock dock) { this.dock = dock; }
}
class Calculator {
    static int summarize(boolean priority) {
        Desk desk = new Desk(new Dock(new Route(priority ? 5 : 2)));
        return desk.dock.route.cost(3);
    }
}
