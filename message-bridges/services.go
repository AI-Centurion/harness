package main

import (
	"fmt"

	instagram "go.mau.fi/mautrix-meta/pkg/igconnector"
	"gopkg.in/yaml.v3"
	"maunium.net/go/mautrix/bridgev2"
)

// service is a messaging service a bridge links. Instagram is the only one.
type service struct {
	// The bridge's side that talks to the service, with its default settings.
	network bridgev2.NetworkConnector
	// The bridge's name for signing in with the cookies of the service's website.
	cookieSignIn string
}

func newService(name string) (service, error) {
	switch name {
	case "instagram":
		network := &instagram.IGConnector{}
		if err := yaml.Unmarshal([]byte(instagram.ExampleConfig), &network.Config); err != nil {
			return service{}, err
		}
		// Harness does not show who is typing, which takes two more connections.
		network.Config.DisableTyping = true
		return service{network, instagram.FlowIDCookies}, nil
	}
	return service{}, fmt.Errorf("unknown service %q", name)
}
