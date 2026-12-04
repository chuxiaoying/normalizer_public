import normalizer.intrinsics.N;

class ChoiceBase { int value; }
class Audit { native void send(int amount); }

class StatePick {
    static final StatePick INSTANCE = new StatePick(new Audit());

    @N.EntryState ChoiceBase seed = new ChoiceBase();
    @N.External private final Audit audit;

    StatePick(Audit audit) { this.audit = audit; }

    int choose(boolean enabled) {
        int captured = this.seed.value;
        if (enabled) audit.send(captured);
        return captured - captured;
    }
}
