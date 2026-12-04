import normalizer.intrinsics.N;

class Profile {
    int score;
    Profile(int score) { this.score = score; }

    long adjustedScore(int bonus) { return (long) score + bonus; }
}

class ProfileService {
    @N.External
    private final ProfileClient client;

    ProfileService(ProfileClient client) {
        this.client = client;
    }

    long score(int accountId) {
        Profile selected = client.fetch(accountId);
        return selected.adjustedScore(5);
    }
}

class ProfileClient {
    native Profile fetch(int accountId) throws ProfileUnavailable;
}

class ProfileUnavailable extends RuntimeException {}

class Beans {
    static final ProfileService ENTRY = new ProfileService(new ProfileClient());
}
