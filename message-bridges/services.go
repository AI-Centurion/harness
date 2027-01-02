package main

import (
	"fmt"

	gmessages "go.mau.fi/mautrix-gmessages/pkg/connector"
	instagram "go.mau.fi/mautrix-meta/pkg/igconnector"
	"gopkg.in/yaml.v3"
	"maunium.net/go/mautrix/bridgev2"
)

// service is a messaging service a bridge links.
type service struct {
	// The bridge's side that talks to the service, with its default settings.
	network bridgev2.NetworkConnector
	// The bridge's name for signing in with the cookies of the service's website.
	cookieSignIn string
}

func newService(name string) (service, error) {
	switch name {
	case "google_messages":
		network := &gmessages.GMConnector{}
		if err := yaml.Unmarshal([]byte(gmessages.ExampleConfig), &network.Config); err != nil {
			return service{}, err
		}
		// The name the phone shows under Device pairing.
		network.Config.DeviceMeta.OS = "Harness"
		return service{network, gmessages.LoginFlowIDGoogle}, nil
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
